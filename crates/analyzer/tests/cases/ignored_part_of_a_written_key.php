<?php

declare(strict_types=1);

namespace IgnoredPartOfAWrittenKey;

/** @ignore-falsable-return */
function false_key(): string|false
{
    return getenv('WORD');
}

/** @ignore-nullable-return */
function null_key(): ?int
{
    return getenv('WORD') === false ? null : 1;
}

/** @return array<string, int> */
function write(): array
{
    $counts = [];
    $counts[false_key()] = 1;

    return $counts;
}

/** @return array<int, array{n: int}> */
function write_below(): array
{
    $rows = [];
    $rows[null_key()]['n'] = 1;

    return $rows;
}

/** @return array<string, array<int, int>> */
function write_both(): array
{
    $rows = [];
    $rows[false_key()][null_key()] = 1;

    return $rows;
}
