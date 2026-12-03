#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
#
# Derived from ModSecurity-apache
# (https://github.com/owasp-modsecurity/ModSecurity-apache) and modified for
# ModSecurity-conector. Upstream notices below are retained; see
# licenses/apache/ORIGIN.md and connectors/apache/SOURCE_MAP.json.

rm -rf autom4te.cache
rm -f aclocal.m4
#case `uname` in Darwin*) glibtoolize --force --copy ;;
#  *) libtoolize --force --copy ;; esac
autoreconf --install
#autoheader
#automake --add-missing --foreign --copy --force-missing
#autoconf --force
rm -rf autom4te.cache
