<?php

declare(strict_types=1);

/** @param-out int $v */
function issue_3126_set_to_int(mixed &$v): void
{
    $v = 1;
}

/** @param list<int> $keys */
function issue_3126_write_then_return(string $value, array $keys): void
{
    foreach ($keys as $k) {
        echo strlen($value);
        if ($k === 1) {
            issue_3126_set_to_int($value);

            return;
        }
    }
}

/** @param list<int> $keys */
function issue_3126_matches_then_return(string $subject, array $keys): void
{
    $matches = 'none';
    foreach ($keys as $k) {
        echo strlen($matches);
        if ($k === 1) {
            preg_match('/a/', $subject, $matches);

            return;
        }
    }
}

/** @param list<int> $keys */
function issue_3126_write_then_continue(string $value, array $keys): void
{
    foreach ($keys as $k) {
        // @mago-expect analysis:possibly-invalid-argument
        echo strlen($value);
        if ($k === 1) {
            issue_3126_set_to_int($value);

            continue;
        }
    }
}

/**
 * @param array<string, list<int>> $map
 * @param-out array<string, list<int>> $map
 */
function issue_3126_append(array &$map, string $key): void
{
    $map[$key][] = 1;
}

/** @param array<string, array{}> $map */
function issue_3126_write_under_isset(array $map, string $key): void
{
    if (isset($map[$key])) {
        issue_3126_append($map, $key);
    }

    if (isset($map[$key]) && $map[$key] !== []) {
        echo 'appended';
    }
}
