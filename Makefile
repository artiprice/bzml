__compiler := cargo
__cl_flags := bloat

all: build

build:
	$(__compiler) $(__cl_flags) --release
	strip target/release/bzml
