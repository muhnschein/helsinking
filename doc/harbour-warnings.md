# Harbour validator warnings

`tools/ci/check-rpm.sh` runs `sdk-harbour-rpmvalidator` on every CI build. Errors fail build. Every warning it may print is listed here with reason; unlisted warning fails build.

- `[/usr/share/applications/harbour-helsinking.desktop] X-Nemo-Application-Type should be silica-qt5 (not a Silica app?)`

  From `X-Nemo-Application-Type=no-invoker`. Game draws with own EGL context, no Silica; booster would preload Qt Quick for nothing.
