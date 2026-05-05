#!/usr/bin/env bash
# Network firewall for Claude Code devcontainer.
# Blocks all outbound traffic except Anthropic inference/auth domains.
# Adapted from github.com/anthropics/claude-code/.devcontainer/init-firewall.sh
#
# Run this script as root inside the container (onCreateCommand).
# Requires iptables and ip6tables to be available.

set -euo pipefail

ALLOWED_DOMAINS=(
    "api.anthropic.com"
    "statsig.anthropic.com"
    "sentry.io"
)

echo "[firewall] Resolving allowed domains..."
ALLOWED_IPS=()
for domain in "${ALLOWED_DOMAINS[@]}"; do
    ips=$(getent ahosts "$domain" 2>/dev/null | awk '{print $1}' | sort -u || true)
    if [ -n "$ips" ]; then
        while IFS= read -r ip; do
            ALLOWED_IPS+=("$ip")
            echo "  [firewall] allow $domain → $ip"
        done <<< "$ips"
    fi
done

echo "[firewall] Installing iptables rules..."

# Allow loopback
iptables -A OUTPUT -o lo -j ACCEPT
ip6tables -A OUTPUT -o lo -j ACCEPT 2>/dev/null || true

# Allow established/related connections (DNS responses, etc.)
iptables -A OUTPUT -m state --state ESTABLISHED,RELATED -j ACCEPT
ip6tables -A OUTPUT -m state --state ESTABLISHED,RELATED -j ACCEPT 2>/dev/null || true

# Allow DNS (UDP/TCP port 53) so domain resolution works
iptables -A OUTPUT -p udp --dport 53 -j ACCEPT
iptables -A OUTPUT -p tcp --dport 53 -j ACCEPT

# Allow whitelisted IPs
for ip in "${ALLOWED_IPS[@]}"; do
    if [[ "$ip" == *:* ]]; then
        ip6tables -A OUTPUT -d "$ip" -j ACCEPT 2>/dev/null || true
    else
        iptables -A OUTPUT -d "$ip" -j ACCEPT
    fi
done

# Drop everything else outbound
iptables -A OUTPUT -j DROP
ip6tables -A OUTPUT -j DROP 2>/dev/null || true

echo "[firewall] Rules installed. Only Anthropic domains are reachable."
echo "[firewall] To allow crate downloads, run inside the container BEFORE enabling this script:"
echo "           cargo fetch   # pre-fetch all deps while network is open"
