-- lanque 0.1.2 -> 0.2.0
-- Adds lanque_rrule_expand. Existing 17 functions are unchanged.

/* <begin connected objects> */
-- src/lib.rs:507
-- lanque::lanque_rrule_expand
CREATE  FUNCTION "lanque_rrule_expand"(
	"dtstart" date, /* Option < Date > */
	"rrule" TEXT, /* Option < String > */
	"window_end" date DEFAULT NULL, /* Option < Date > */
	"max_results" INT DEFAULT 1000 /* i32 */
) RETURNS date[] /* Vec < Date > */
IMMUTABLE PARALLEL SAFE
LANGUAGE c /* Rust */
AS 'MODULE_PATHNAME', 'lanque_rrule_expand_wrapper';
/* </end connected objects> */
