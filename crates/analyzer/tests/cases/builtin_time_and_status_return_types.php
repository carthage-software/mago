<?php

declare(strict_types=1);

function builtin_localtime_parts(int $timestamp): int
{
    return localtime($timestamp, true)['tm_sec'] + localtime($timestamp)[2] + localtime(associative: true)['tm_isdst'];
}

/** @return non-falsy-string */
function builtin_microtime_string(): string
{
    return microtime();
}

/** @return 0|1|2 */
function builtin_session_status(): int
{
    return session_status();
}

/** @return int<0, 3> */
function builtin_connection_status(): int
{
    return connection_status();
}
