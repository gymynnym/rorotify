package relay

import (
	"errors"
	"net"

	"github.com/pion/turn/v5"

	"github.com/gymynnym/rorotify/apps/server/internal/gam"
)

const (
	realm        = "rorotify-gam"
	minRelayPort = 49152
	maxRelayPort = 49252
)

type Config struct {
	Listen            string
	PublicIP          string
	AllowPrivatePeers bool
}

type Server struct {
	*turn.Server
	host        string
	credentials credentials
}

func Start(config Config) (*Server, error) {
	ip := net.ParseIP(config.PublicIP)
	if ip == nil {
		return nil, errors.New("GAM_TURN_PUBLIC_IP must be a valid IP address")
	}
	udp, err := net.ListenPacket("udp4", config.Listen)
	if err != nil {
		return nil, err
	}
	tcp, err := net.Listen("tcp4", udp.LocalAddr().String())
	if err != nil {
		_ = udp.Close()
		return nil, err
	}

	auth := newCredentials()
	server, err := turn.NewServer(turn.ServerConfig{
		Realm:       realm,
		AuthHandler: auth.authenticate,
		PacketConnConfigs: []turn.PacketConnConfig{{
			PacketConn:            udp,
			RelayAddressGenerator: relayAddresses(ip),
			PermissionHandler:     config.allowPeer,
		}},
		ListenerConfigs: []turn.ListenerConfig{{
			Listener:              tcp,
			RelayAddressGenerator: relayAddresses(ip),
			PermissionHandler:     config.allowPeer,
		}},
	})
	if err != nil {
		_ = udp.Close()
		_ = tcp.Close()
		return nil, err
	}
	_, port, _ := net.SplitHostPort(udp.LocalAddr().String())
	return &Server{
		Server:      server,
		host:        net.JoinHostPort(config.PublicIP, port),
		credentials: auth,
	}, nil
}

func relayAddresses(ip net.IP) *turn.RelayAddressGeneratorPortRange {
	return &turn.RelayAddressGeneratorPortRange{
		RelayAddress: ip,
		Address:      "0.0.0.0",
		MinPort:      minRelayPort,
		MaxPort:      maxRelayPort,
	}
}

func (config Config) allowPeer(_ net.Addr, peer net.IP) bool {
	if config.AllowPrivatePeers {
		return !peer.IsMulticast() && !peer.IsUnspecified()
	}
	return peer.IsGlobalUnicast() && !peer.IsPrivate() && !peer.IsLoopback()
}

func (s *Server) ICEServers(id string) []gam.ICEServer {
	username, password := s.credentials.issue(id)
	return []gam.ICEServer{
		{URLs: []string{"stun:" + s.host}},
		{
			URLs: []string{
				"turn:" + s.host + "?transport=udp",
				"turn:" + s.host + "?transport=tcp",
			},
			Username:   username,
			Credential: password,
		},
	}
}
