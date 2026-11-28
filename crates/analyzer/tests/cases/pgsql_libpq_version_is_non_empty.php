<?php

declare(strict_types=1);

/** @return non-empty-string */
function pgsql_libpq_version(): string
{
    return PGSQL_LIBPQ_VERSION;
}
