# Ubuntu 26.04 LTS with systemd as PID 1, and a lingering user whose manager starts at boot.
FROM ubuntu:resolute-20261123

RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-install-recommends \
        curl dbus-user-session jq python3 systemd systemd-sysv \
    && rm -rf /var/lib/apt/lists/*

# A file in /var/lib/systemd/linger is what `loginctl enable-linger` writes.
RUN useradd --create-home --uid 1001 tester \
    && mkdir -p /var/lib/systemd/linger \
    && touch /var/lib/systemd/linger/tester

COPY hearth /usr/local/bin/hearth
COPY units/ /home/tester/.config/systemd/user/
COPY www/ /home/tester/www/
RUN chown -R tester:tester /home/tester

STOPSIGNAL SIGRTMIN+3
CMD ["/sbin/init"]
