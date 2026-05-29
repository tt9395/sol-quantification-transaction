REGISTRY := registry.example.invalid
CORE_IMAGE_NAME := ops-python
EVENT_FLOW_IMAGE_NAME := event-flow
EXEC_HUB_IMAGE_NAME := ts
TOKEN_CREATION_SUB_IMAGE_NAME := tcs
TOKEN_TRADE_SUB_IMAGE_NAME := tts
TOKEN_SELECTION_EXPORT_IMAGE_NAME := tse
PREDICTOR_IMAGE_NAME := pd

.PHONY: start-db
start-db:
	cd docker && docker-compose up -d

.PHONY: connect-db
connect-db:
	cd docker && docker-compose exec db psql -U postgres -d ops_core

.PHONY: db-migrate
db-migrate:
	flyway migrate

.PHONE: db-prepare
db-prepare:
	cd crates/exec_core && cargo sqlx prepare

.PHONY: download-bn-data
download-bn-data:
	python python/fetcher/fetcher_cli.py binance instruments
	python python/fetcher/fetcher_cli.py binance funding-rates --mode historical --days 5
	python python/fetcher/fetcher_cli.py binance mark-prices --mode historical --days 5
	python python/fetcher/fetcher_cli.py binance contract-prices --mode historical --days 5

.PHONY: download-okx-data
download-okx-data:
	python python/fetcher/fetcher_cli.py okx instruments
	python python/fetcher/fetcher_cli.py okx funding-rates --mode historical --days 5
	python python/fetcher/fetcher_cli.py okx mark-prices --mode historical --days 5
	python python/fetcher/fetcher_cli.py okx contract-prices --mode historical --days 5

define get_docker_tag
$(shell if git describe --tags --exact-match 2>/dev/null >/dev/null; then \
	git describe --tags --exact-match 2>/dev/null; \
else \
	echo "$$(git rev-parse --abbrev-ref HEAD | tr '/' '-')-$$(git rev-parse --short HEAD)"; \
fi)
endef

define build_docker_image
	$(eval DOCKER_TAG=$(call get_docker_tag))
	docker build \
		-t $(REGISTRY)/$(1):$(DOCKER_TAG) \
		-t $(REGISTRY)/$(1):latest \
		-f $(2) .
	@echo "Built image $(REGISTRY)/$(1):$(DOCKER_TAG)"
endef

define push_docker_image
	$(eval DOCKER_TAG=$(call get_docker_tag))
	docker push $(REGISTRY)/$(1):$(DOCKER_TAG)
	docker push $(REGISTRY)/$(1):latest
	@echo "Pushed images:"
	@echo "  - $(REGISTRY)/$(1):$(DOCKER_TAG)"
	@echo "  - $(REGISTRY)/$(1):latest"
endef

define docker_targets
.PHONY: build-$(1)-docker
.PHONY: push-$(1)-docker
build-$(1)-docker:
	$(call build_docker_image,$(2),$(3))

push-$(1)-docker: build-$(1)-docker
	$(call push_docker_image,$(2))
endef

$(eval $(call docker_targets,python,$(CORE_IMAGE_NAME),docker/python.dockerfile))
$(eval $(call docker_targets,event-seed-worker,$(TOKEN_CREATION_SUB_IMAGE_NAME),docker/python.dockerfile))
$(eval $(call docker_targets,event-stream-worker,$(TOKEN_TRADE_SUB_IMAGE_NAME),docker/python.dockerfile))
$(eval $(call docker_targets,exec-hub,$(EXEC_HUB_IMAGE_NAME),crates/exec_core/Dockerfile))
$(eval $(call docker_targets,sample-export,$(TOKEN_SELECTION_EXPORT_IMAGE_NAME),python/event_flow/sample_exporter/Dockerfile))
$(eval $(call docker_targets,predictor,$(PREDICTOR_IMAGE_NAME),python/event_flow/predictor/Dockerfile))

.PHONY: run-test-callstatic-example-buy
run-test-callstatic-example:
	cd crates/exec_core && cargo run --example test_callstatic -- \
	--api-key "${CALLSTATIC_API_KEY}" \
	--rpc-url "${SOL_RPC_ENDPOINT}" \
	--mint "J1yg7VkfUS2T5YKBaqXwZSFUR4hmXc83fB4eomsbpump" \
	--action "buy" \
	--amount-sol 1000000 \
	--slippage 0.01 \
	--priority-fee 900000 \
	--private-key "${SOL_PRIVATE_KEY}"

.PHONY: run-test-callstatic-example-sell
run-test-callstatic-example-sell:
	cd crates/exec_core && cargo run --example test_callstatic -- \
	--api-key "${CALLSTATIC_API_KEY}" \
	--rpc-url "${SOL_RPC_ENDPOINT}" \
	--mint "J1yg7VkfUS2T5YKBaqXwZSFUR4hmXc83fB4eomsbpump" \
	--action "sell" \
	--priority-fee 900000 \
	--private-key "${SOL_PRIVATE_KEY}"

.PHONY: run-inspect-event-logs
run-inspect-event-logs:
	cd crates/exec_core && cargo run --example inspect_event_logs -- \
	--rpc-url "${SOL_RPC_ENDPOINT}" \
	--signature "${TX_SIGNATURE}"

.PHONY: fmt
fmt:
	cargo fmt -- --config imports_granularity=Crate,group_imports=StdExternalCrate

.PHONY: doc
doc:
	cargo doc --open
