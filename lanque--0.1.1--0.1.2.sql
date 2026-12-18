-- lanque 0.1.1 -> 0.1.2
-- No SQL objects change in this release: all 17 functions keep the same names and signatures.
-- The change (NULL arguments that are not allowed now raise SQLSTATE 22004 with the message
-- <function_name>: argument "<param>" must not be NULL, instead of XX000 "argument N must not be null")
-- is entirely in the shared library, so installing the 0.1.2 library and running
-- ALTER EXTENSION lanque UPDATE TO '0.1.2' is enough.
-- complain if script is run standalone outside ALTER EXTENSION
\echo Use "ALTER EXTENSION lanque UPDATE TO '0.1.2'" to load this file. \quit
