<?php

declare(strict_types=1);

/** @return non-empty-list<string> */
function split_line(string $line): array
{
    return [$line];
}

function first_word(string $line): string
{
    $parts = split_line($line);
    if ($parts[0]) {
        $parts[0] = trim($parts[0]);
    }

    return $parts[0];
}

/** @param list<string> $parts */
function trimmed_first_item(array $parts): string
{
    if ($parts[0]) {
        $parts[0] = trim($parts[0]);
    }

    return $parts[0];
}

/** @param list<int> $numbers */
function raised_first_number(array $numbers): int
{
    if ($numbers[0] < 5) {
        $numbers[0]++;
    }

    return $numbers[0];
}

/**
 * @param array<string, string> $row
 *
 * @return array{name: non-empty-string, ...<string, string>}
 */
function row_with_a_name(array $row): array
{
    if ($row['name'] === '') {
        exit('no name');
    }

    return $row;
}

/** @param array<string, string|int> $row */
function number_in_a_copy(array $row): int
{
    if (is_string($row['count'])) {
        return 0;
    }

    $copy = $row;

    return $copy['count'];
}

/**
 * @param array<string, string|int> $row
 *
 * @return Closure(): int
 */
function number_in_a_closure(array $row): Closure
{
    if (is_string($row['count'])) {
        return static fn(): int => 0;
    }

    return static fn(): int => $row['count'];
}
