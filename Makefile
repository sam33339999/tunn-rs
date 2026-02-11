SHELL := /bin/bash

COMPOSE := docker compose
COMPOSE_ALL_PROFILES := $(COMPOSE) --profile app --profile monitoring

.PHONY: help init-env up up-app up-monitoring up-full down restart rebuild-app ps logs

help: ## Show available commands
	@grep -E '^[a-zA-Z0-9_-]+:.*?## ' Makefile | awk 'BEGIN {FS = ":.*?## "}; {printf "%-18s %s\n", $$1, $$2}'

init-env: ## Create .env from .env.example if missing
	@if [ ! -f .env ]; then cp .env.example .env; echo "Created .env from .env.example"; else echo ".env already exists"; fi

up: init-env ## Start core infra (postgres + caddy)
	$(COMPOSE) up -d postgres caddy

up-app: init-env ## Start app in Docker (includes core infra)
	$(COMPOSE) --profile app up -d postgres caddy app

up-monitoring: init-env ## Start monitoring stack (includes core infra)
	$(COMPOSE) --profile monitoring up -d postgres caddy prometheus grafana

up-full: init-env ## Start everything (core + app + monitoring)
	$(COMPOSE_ALL_PROFILES) up -d

down: ## Stop all services across profiles and remove orphans
	$(COMPOSE_ALL_PROFILES) down --remove-orphans

restart: ## Restart core infra (postgres + caddy)
	$(MAKE) down
	$(MAKE) up

rebuild-app: init-env ## Rebuild app image and recreate app container
	$(COMPOSE) --profile app build --no-cache app
	$(COMPOSE) --profile app up -d --force-recreate app

ps: ## Show project containers
	$(COMPOSE) ps --all

logs: ## Tail logs for all compose services
	$(COMPOSE) logs -f --tail=120
