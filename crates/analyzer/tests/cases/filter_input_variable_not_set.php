<?php

declare(strict_types=1);

function filter_input_missing_is_null(): string|false|null
{
    return filter_input(INPUT_GET, 'name');
}

function filter_input_sanitize_not_only_string(): string
{
    // @mago-expect analysis:nullable-return-statement,falsable-return-statement,invalid-return-statement
    return filter_input(INPUT_GET, 'name', FILTER_SANITIZE_SPECIAL_CHARS);
}

function filter_input_missing_is_false_under_null_on_failure(): int|null
{
    // @mago-expect analysis:invalid-return-statement,falsable-return-statement
    return filter_input(INPUT_GET, 'id', FILTER_VALIDATE_INT, FILTER_NULL_ON_FAILURE);
}

function filter_input_missing_gives_default(): int|false
{
    return filter_input(INPUT_GET, 'id', FILTER_VALIDATE_INT, ['options' => ['default' => 5]]);
}
