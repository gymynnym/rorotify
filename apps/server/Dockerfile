FROM --platform=$BUILDPLATFORM golang:1.27-alpine AS builder

WORKDIR /src

COPY go.mod go.sum ./
RUN go mod download

COPY . .

ARG TARGETOS
ARG TARGETARCH
ARG VERSION=dev

RUN CGO_ENABLED=0 GOOS=${TARGETOS:-linux} GOARCH=${TARGETARCH:-amd64} \
    go build -mod=readonly -trimpath \
    -ldflags "-s -w -X main.version=${VERSION}" \
    -o /out/rorotify-server .

FROM gcr.io/distroless/static-debian12:nonroot

COPY --from=builder /out/rorotify-server /usr/local/bin/rorotify-server

ENV GAM_LISTEN=0.0.0.0:8787 \
    GAM_TURN_LISTEN=0.0.0.0:3478

EXPOSE 8787/tcp 3478/tcp 3478/udp

ENTRYPOINT ["/usr/local/bin/rorotify-server"]
