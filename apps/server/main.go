package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"log"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/gymynnym/rorotify/apps/server/internal/control"
	"github.com/gymynnym/rorotify/apps/server/internal/gam"
	"github.com/gymynnym/rorotify/apps/server/internal/relay"
)

var version = "dev"

func main() {
	showVersion := flag.Bool("version", false, "Print the server version and exit")
	flag.Parse()
	if *showVersion {
		fmt.Println("rorotify-server", version)
		return
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	if err := run(ctx); err != nil {
		log.Fatal(err)
	}
}

func run(ctx context.Context) error {
	turnServer, err := relay.Start(relay.Config{
		Listen:            env("GAM_TURN_LISTEN", "127.0.0.1:3478"),
		PublicIP:          env("GAM_TURN_PUBLIC_IP", "127.0.0.1"),
		AllowPrivatePeers: os.Getenv("GAM_ALLOW_PRIVATE_PEERS") == "true",
	})
	if err != nil {
		return err
	}
	defer func() { _ = turnServer.Close() }()

	hub, err := gam.NewHub(turnServer.ICEServers)
	if err != nil {
		return fmt.Errorf("failed to initialize gam cryptography: %w", err)
	}

	server := &http.Server{
		Addr:              env("GAM_LISTEN", "127.0.0.1:8787"),
		Handler:           control.Router(hub, os.Getenv("GAM_ORIGIN")),
		ReadHeaderTimeout: 5 * time.Second,
		IdleTimeout:       30 * time.Second,
	}
	log.Printf("Gam control server listening on %s", server.Addr)
	return serve(ctx, server, hub)
}

func serve(ctx context.Context, server *http.Server, hub *gam.Hub) error {
	stopped := make(chan error, 1)
	go func() { stopped <- server.ListenAndServe() }()

	ticker := time.NewTicker(time.Second)
	defer ticker.Stop()
	for {
		select {
		case <-ticker.C:
			hub.Expire()
		case <-ctx.Done():
			shutdown, cancel := context.WithTimeout(context.Background(), 5*time.Second)
			defer cancel()
			return server.Shutdown(shutdown)
		case err := <-stopped:
			if errors.Is(err, http.ErrServerClosed) {
				return nil
			}
			return fmt.Errorf("failed to start gam control server: %w", err)
		}
	}
}

func env(name, fallback string) string {
	if value := os.Getenv(name); value != "" {
		return value
	}
	return fallback
}
