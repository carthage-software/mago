<?php

declare(strict_types=1);

/** @param array{a: string|null} $row */
function keyed(array $row, string $a): string
{
    echo $a;
    /** @var string $a */
    ['a' => $a] = $row;

    return $a;
}

/** @param list{int|null, string|null} $pair */
function positional(array $pair, int $first): string
{
    echo $first;
    /**
     * @var int $first
     * @var string $second
     */
    [$first, $second] = $pair;

    return $second . $first;
}
