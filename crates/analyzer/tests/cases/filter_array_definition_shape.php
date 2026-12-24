<?php

declare(strict_types=1);

/**
 * @param array{host: string, port: string, extra?: string} $input
 *
 * @return array{host: false|string, port: false|int, extra: int|null, missing: null}
 */
function filter_known_input(array $input): array
{
    return filter_var_array($input, [
        'host' => ['filter' => FILTER_VALIDATE_DOMAIN],
        'port' => FILTER_VALIDATE_INT,
        'extra' => ['filter' => FILTER_VALIDATE_INT, 'flags' => FILTER_NULL_ON_FAILURE],
        'missing' => FILTER_VALIDATE_INT,
    ]);
}

/**
 * @param array{port: string, extra?: string} $input
 *
 * @return array{port: int, extra?: false|int}
 */
function filter_without_empty(array $input): array
{
    return filter_var_array(
        $input,
        [
            'port' => ['filter' => FILTER_VALIDATE_INT, 'options' => ['default' => 0]],
            'extra' => FILTER_VALIDATE_INT,
            'missing' => FILTER_VALIDATE_INT,
        ],
        false,
    );
}

/**
 * @return array{host: false|null|string, port: false|int|null}|null
 */
function filter_request(): ?array
{
    return filter_input_array(INPUT_GET, [
        'host' => ['filter' => FILTER_VALIDATE_DOMAIN],
        'port' => ['filter' => FILTER_VALIDATE_INT],
    ]);
}

/**
 * @return array{port: false|int}
 */
function filter_request_without_null(): array
{
    // @mago-expect analysis:nullable-return-statement,invalid-return-statement
    return filter_input_array(INPUT_GET, ['port' => FILTER_VALIDATE_INT], false);
}
