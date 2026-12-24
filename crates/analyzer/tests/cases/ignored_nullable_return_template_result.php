<?php

declare(strict_types=1);

/**
 * @return int|null
 *
 * @ignore-nullable-return
 */
function number(): ?int
{
    return 1;
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return T
 */
function keep(mixed $value): mixed
{
    return $value;
}

function next_number(): int
{
    return keep(number()) + 1;
}

echo next_number();
