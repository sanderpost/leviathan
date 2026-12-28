.PHONY: app run dev test core bindings desktop-dev desktop-release clean

app:
	./scripts/build.sh release

run: app
	open build/Leviathan.app

dev:
	./scripts/build.sh debug
	open "build/Leviathan Dev.app"

test:
	cd core && cargo test -- --test-threads=1
	cd bindings && cargo test -- --test-threads=1
	./scripts/test-bindings.sh

core:
	cd core && MACOSX_DEPLOYMENT_TARGET=14.0 cargo build --release

bindings:
	./scripts/generate-bindings.sh release

desktop-dev:
	cargo run --manifest-path desktop/Cargo.toml

desktop-release:
	cargo build --release --manifest-path desktop/Cargo.toml

clean:
	rm -rf build core/target bindings/target desktop/target app/.build app/Sources/Leviathan/Generated app/Sources/LeviathanFFI
