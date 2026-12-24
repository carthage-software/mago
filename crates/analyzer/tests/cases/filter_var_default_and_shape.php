<?php

/** @param array<string> $array */
function array_is_wrong_shape(array $array): false
{
    return filter_var($array, FILTER_VALIDATE_INT, ['options' => ['default' => 1]]);
}

function scalar_is_wrong_shape(string $string): false
{
    return filter_var($string, FILTER_VALIDATE_INT, ['options' => ['default' => 1], 'flags' => FILTER_REQUIRE_ARRAY]);
}

function default_replaces_failure(string $string): int
{
    return filter_var($string, FILTER_VALIDATE_INT, ['options' => ['default' => 1]]);
}

function mixed_may_be_wrong_shape(mixed $value): int
{
    // @mago-expect analysis:falsable-return-statement,invalid-return-statement
    return filter_var($value, FILTER_VALIDATE_INT, ['options' => ['default' => 1]]);
}
