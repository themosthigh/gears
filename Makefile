# Usage: make build dmg | make install dmg | make build flatpak | make install flatpak
# The verb (build/install) and the target (dmg/flatpak) are separate goals;
# the verb reads its target from the command line.

TARGET := $(firstword $(filter dmg flatpak,$(MAKECMDGOALS)))

.PHONY: build install dmg flatpak

build install:
	@[ -n "$(TARGET)" ] || { echo "usage: make $@ dmg|flatpak" >&2; exit 1; }
	@scripts/bundle/$(TARGET).sh $@

# Targets only select the platform; the verb does the work.
dmg flatpak:
	@:
