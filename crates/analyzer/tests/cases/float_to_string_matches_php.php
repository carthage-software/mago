<?php

declare(strict_types=1);

/** @return '100' */
function whole_float(): string
{
    return '' . 100.0;
}

/** @return '0.3' */
function rounded_float(): string
{
    return (string) 0.30000000000000004;
}

/** @return '0.33333333333333' */
function third(): string
{
    return (string) 0.3333333333333333;
}

/** @return '12345678901234' */
function fourteen_digits(): string
{
    return (string) 12345678901234.0;
}

/** @return '1.0E+15' */
function large_float(): string
{
    return (string) 1e15;
}

/** @return 'v1.2345678901235E+17' */
function prefixed_large_float(): string
{
    return 'v' . 123456789012345678.0;
}

/** @return '0.0001' */
function small_float(): string
{
    return (string) 0.0001;
}

/** @return '-1.5E-7' */
function tiny_negative_float(): string
{
    return (string) -1.5e-7;
}

function is_infinite_label(float $f): bool
{
    return 'x' . $f === 'xINF';
}

/** @return non-empty-string */
function any_float_label(float $f): string
{
    return '' . $f;
}

/** @return lowercase-string */
function lowercase_label(float $f): string
{
    // @mago-expect analysis:invalid-return-statement
    return 'x' . $f;
}
