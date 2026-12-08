<?php

declare(strict_types=1);

/** @param callable-object&Countable $value */
function callable_first(object $value): int
{
    return count($value);
}

/** @param Countable&callable-object $value */
function interface_first(object $value): int
{
    return count($value);
}
