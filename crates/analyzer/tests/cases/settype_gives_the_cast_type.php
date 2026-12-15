<?php

declare(strict_types=1);

function settype_to_int(string $value): int
{
    settype($value, 'int');

    return $value;
}

function settype_to_float(string $value): float
{
    settype($value, 'double');

    return $value;
}

/** @return array<array-key, mixed> */
function settype_to_array(string $value): array
{
    settype($value, 'array');

    return $value;
}

function settype_to_bool(string $value): bool
{
    settype($value, 'boolean');

    return $value;
}

function settype_to_null(string $value): null
{
    settype($value, 'null');

    return $value;
}
