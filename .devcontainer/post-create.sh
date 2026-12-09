#!/usr/bin/env bash
set -euo pipefail
sudo apt-get update
sudo apt-get install -y --no-install-recommends postgresql postgresql-contrib
sudo service postgresql start
sudo -u postgres psql -c "ALTER USER postgres PASSWORD 'postgres';"
if [ "$(sudo -u postgres psql -tAc "SELECT 1 FROM pg_database WHERE datname='dropqueue'")" != "1" ]; then sudo -u postgres createdb dropqueue; fi
python3 -m venv .venv
if [ -f requirements-dev.txt ]; then .venv/bin/python -m pip install -r requirements-dev.txt; fi
if [ -f pyproject.toml ]; then .venv/bin/python -m pip install --no-deps -e .; fi
rustup component add rustfmt clippy
if [ -f package.json ]; then npm ci; fi
if [ ! -f .env ]; then cp .env.example .env; fi
