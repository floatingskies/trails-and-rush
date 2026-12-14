LUA ?= lua
PREFIX ?= /usr/local

.PHONY: test build install uninstall

test:
	$(LUA) tests/run.lua

build:
	$(LUA) bin/moonstone --version
	$(LUA) tests/run.lua

install:
	install -d $(DESTDIR)$(PREFIX)/bin $(DESTDIR)$(PREFIX)/lib/lua-on-moonstone
	install -m755 bin/moonstone $(DESTDIR)$(PREFIX)/bin/moonstone
	cp -r src $(DESTDIR)$(PREFIX)/lib/lua-on-moonstone/src
	cp -r scaffold $(DESTDIR)$(PREFIX)/lib/lua-on-moonstone/scaffold

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/moonstone
	rm -rf $(DESTDIR)$(PREFIX)/lib/lua-on-moonstone
