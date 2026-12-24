<?php

function accept_three(int $a, int|string $b, int $c = 0): void
{
    echo $a, $b, $c;
}

function strict_two(string $a, int $b = 0): void
{
    echo $a, $b;
}

/**
 * @param array{0: int, 1: string}|array{1: int, 2: string} $always_two
 * @param array{0: string, 1?: int}|array{0?: string, 1: int} $late_first
 */
function check(array $always_two, array $late_first): void
{
    accept_three(...$always_two);

    // @mago-expect analysis:possibly-invalid-argument
    strict_two(...$late_first);
}
