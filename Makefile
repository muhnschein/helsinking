# SPDX-License-Identifier: GPL-3.0-or-later

CARGO ?= cargo
HOST_FEATURES = --no-default-features --features harbour-helsinking/window
SDK_IMAGE ?= mirror.gcr.io/coderus/sailfishos-platform-sdk-aarch64:5.2.0.15@sha256:e5f7596d14502746b308c3dde36f65fc25d7f76c45a01acaed56a1f55b76f592
TARGET ?= SailfishOS-5.2.0.15-aarch64
export SDK_IMAGE TARGET

.PHONY: check comments-check waits-check fmt-check clippy test desktop rpm check-rpm clean

check: fmt-check comments-check waits-check clippy test

comments-check:
	python3 tools/no_comments_test.py
	python3 tools/no_comments.py

waits-check:
	python3 tools/test_waits_test.py
	python3 tools/test_waits.py

fmt-check:
	$(CARGO) fmt --all -- --check

clippy:
	$(CARGO) clippy --workspace --all-targets --locked $(HOST_FEATURES) -- -D warnings

test:
	$(CARGO) test --workspace --locked $(HOST_FEATURES)

desktop:
	$(CARGO) run -p harbour-helsinking

rpm:
	./tools/ci/build-rpm.sh

check-rpm:
	./tools/ci/check-rpm.sh

clean:
	$(CARGO) clean
	rm -rf RPMS prebuilt build-sdk-cross
