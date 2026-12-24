<?php

declare(strict_types=1);

/**
 * @param numeric-string $value
 */
function takes_numeric(string $value): string
{
    return $value;
}

/**
 * @param finite-float $price
 */
function price(float $price): string
{
    return takes_numeric(strval($price));
}

/**
 * @param finite-float $amount
 */
function amount(float $amount): string
{
    return takes_numeric(sprintf('%.2f', $amount));
}

function counter(int $count): string
{
    return takes_numeric(sprintf('%05d', $count)) . takes_numeric(sprintf('%-5d', $count));
}

function any_float(float $value): string
{
    // @mago-expect analysis:possibly-invalid-argument
    return takes_numeric(sprintf('%.2f', $value));
}

function custom_padding(int $count): string
{
    // @mago-expect analysis:possibly-invalid-argument
    return takes_numeric(sprintf("%'x5d", $count));
}
