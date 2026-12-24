<?php

declare(strict_types=1);

/**
 * @return finite-float|false
 */
function parse(string $input): float|false
{
    return filter_var($input, FILTER_VALIDATE_FLOAT);
}

/**
 * @return finite-float|null
 */
function parse_or_null(string $input): ?float
{
    return filter_var($input, FILTER_VALIDATE_FLOAT, FILTER_NULL_ON_FAILURE);
}
