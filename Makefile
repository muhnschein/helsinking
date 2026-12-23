# SPDX-License-Identifier: GPL-3.0-or-later

CARGO ?= cargo
HOST_FEATURES = --no-default-features --features harbour-helsinking/window
SDK_IMAGE ?= mirror.gcr.io/coderus/sailfishos-platform-sdk-aarch64:5.2.0.15@sha256:e5f7596d14502746b308c3dde36f65fc25d7f76c45a01acaed56a1f55b76f592
TARGET ?= SailfishOS-5.2.0.15-aarch64
export SDK_IMAGE TARGET
CARGO_TARGET_DIR ?= $(CURDIR)/target
export CARGO_TARGET_DIR

.PHONY: check comments-check waits-check fmt-check clippy test smoke coverage clippy-report desktop rpm check-rpm

check: fmt-check comments-check waits-check clippy test smoke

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

smoke:
	$(CARGO) build -p harbour-helsinking --locked $(HOST_FEATURES)
	python3 tools/smoke.py "$(CARGO_TARGET_DIR)/debug/harbour-helsinking" $(SMOKE_SHOT)

coverage:
	mkdir -p coverage
	./tools/ci/coverage.sh coverage/lcov.info
	python3 -m coverage run --data-file=coverage/python.data --include='tools/*' tools/no_comments_test.py
	python3 -m coverage run --append --data-file=coverage/python.data --include='tools/*' tools/test_waits_test.py
	python3 -m coverage xml --data-file=coverage/python.data -o coverage/python.xml

clippy-report:
	mkdir -p coverage
	$(CARGO) clippy --workspace --all-targets --locked $(HOST_FEATURES) --message-format=json > coverage/clippy.json

desktop:
	$(CARGO) run -p harbour-helsinking

rpm:
	env -u CARGO_TARGET_DIR ./tools/ci/build-rpm.sh

check-rpm:
	./tools/ci/check-rpm.sh
