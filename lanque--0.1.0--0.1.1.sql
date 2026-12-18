-- lanque 0.1.0 -> 0.1.1
-- No SQL objects change in this release: all 17 functions keep the same names and signatures.
-- The change (+/-infinity scalar date/timestamptz inputs are rejected with SQLSTATE 22008) is
-- entirely in the shared library, so installing the 0.1.1 library and running
-- ALTER EXTENSION lanque UPDATE TO '0.1.1' is enough.
-- complain if script is run standalone outside ALTER EXTENSION
\echo Use "ALTER EXTENSION lanque UPDATE TO '0.1.1'" to load this file. \quit
