<?php

declare(strict_types=1);

/** @param list<string|null> $parts */
function trimmed_unless_empty(array $parts): ?string
{
    if ($parts[0]) {
        $parts[0] = trim($parts[0]);
    }

    return $parts[0];
}

/** @param list<string|null> $parts */
function trimmed_unless_null(array $parts): ?string
{
    if ($parts[0] === null) {
        echo 'none';
    } else {
        $parts[0] = trim($parts[0]);
    }

    return $parts[0];
}

/** @param list<string|null> $parts */
function trimmed_unless_is_null(array $parts): ?string
{
    if (!is_null($parts[0])) {
        $parts[0] = trim($parts[0]);
    }

    return $parts[0];
}

/** @param list<string|null> $parts */
function taken_apart(array $parts): ?string
{
    if ($parts[0] === null) {
        echo 'none';
    }

    [$first] = $parts;

    return $first;
}

/** @param list<string|null> $parts */
function read_from_a_copy(array $parts): ?string
{
    if ($parts[0] !== null) {
        return 'some';
    }

    $copy = $parts;

    return $copy[0];
}

/**
 * @param list<string|int|null> $parts
 *
 * @return list{int|null, ...<string|int|null>}
 */
function list_with_a_number(array $parts): array
{
    if (is_string($parts[0])) {
        exit('a string');
    }

    return $parts;
}
