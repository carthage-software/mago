<?php

declare(strict_types=1);

/** @param array<string, array{port: int}> $servers */
function item_may_be_missing_after_if_on_nested_isset(array $servers): int
{
    if (isset($servers['main']['port'])) {
        echo 'configured';
    }

    $main = $servers['main'] ?? null;

    return $main === null ? 80 : $main['port'];
}

/** @param array<string, array{port: int}> $servers */
function item_is_set_inside_if_on_nested_isset(array $servers): int
{
    if (isset($servers['main']['port'])) {
        return $servers['main']['port'];
    }

    return 80;
}
