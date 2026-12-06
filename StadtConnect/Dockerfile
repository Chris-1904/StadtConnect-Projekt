FROM ghcr.io/nginx/nginx-unprivileged:1.30.8-alpine-slim@sha256:bb9e3d088ffe714630d4b7bc8f76dd27dd905b24c4436819069555db5fd81e00
USER root
RUN apk upgrade --no-cache
USER 101
COPY StadtConnect/nginx.conf /etc/nginx/conf.d/default.conf
COPY --chmod=755 StadtConnect/docker/map-config.sh /docker-entrypoint.d/40-map-config.sh
COPY --chmod=755 StadtConnect/docker/proxy-config.sh /docker-entrypoint.d/41-proxy-config.sh
COPY StadtConnect/index.html StadtConnect/styles.css StadtConnect/app.js StadtConnect/api.js StadtConnect/berlin-time.js StadtConnect/date-input.js StadtConnect/geo.js StadtConnect/place-info.js StadtConnect/place-data.js /srv/stadtconnect/
COPY StadtConnect/data/catalog.js StadtConnect/data/QUELLEN.md /srv/stadtconnect/data/
COPY StadtConnect/assets/vendor/leaflet/leaflet.css StadtConnect/assets/vendor/leaflet/leaflet.js /srv/stadtconnect/assets/vendor/leaflet/
COPY StadtConnect/assets/vendor/leaflet/images/layers.png StadtConnect/assets/vendor/leaflet/images/layers-2x.png StadtConnect/assets/vendor/leaflet/images/marker-icon.png StadtConnect/assets/vendor/leaflet/images/marker-icon-2x.png StadtConnect/assets/vendor/leaflet/images/marker-shadow.png /srv/stadtconnect/assets/vendor/leaflet/images/
COPY StadtConnect/assets/vendor/markercluster/MarkerCluster.css StadtConnect/assets/vendor/markercluster/MarkerCluster.Default.css StadtConnect/assets/vendor/markercluster/leaflet.markercluster.js /srv/stadtconnect/assets/vendor/markercluster/
COPY StadtConnect/assets/vendor/leaflet/LICENSE /usr/share/licenses/leaflet/LICENSE
COPY StadtConnect/assets/vendor/markercluster/LICENSE /usr/share/licenses/markercluster/LICENSE
