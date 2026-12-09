<?php

declare(strict_types=1);

/**
 * @throws JsonException
 */
function encode(mixed $value): string
{
    return json_encode($value, JSON_THROW_ON_ERROR);
}

/**
 * @throws JsonException
 */
function encode_past_depth(): string
{
    return json_encode([[1]], JSON_THROW_ON_ERROR, 1);
}

/**
 * @throws JsonException
 */
function decode(string $json): mixed
{
    return json_decode($json, flags: JSON_THROW_ON_ERROR);
}

/**
 * @throws JsonException
 */
function decode_with_flags(string $json, int $flags): mixed
{
    return json_decode($json, true, 512, $flags | JSON_THROW_ON_ERROR);
}

function encode_without_flag(mixed $value): string|false
{
    return json_encode($value);
}

function encode_partial_output(mixed $value, int $flags): string
{
    return json_encode($value, $flags | JSON_THROW_ON_ERROR | JSON_PARTIAL_OUTPUT_ON_ERROR);
}

function encode_always_encodable(int $value): string
{
    return json_encode(['value' => $value], JSON_THROW_ON_ERROR);
}

function decode_without_flag(string $json, int $flags): mixed
{
    return json_decode($json, true, 512, $flags);
}

function encode_ignored_malformed_key(): string
{
    return json_encode(["\xff" => 1], JSON_THROW_ON_ERROR | JSON_INVALID_UTF8_IGNORE);
}

function encode_partial_output_in_parentheses(mixed $value, int $flags): string
{
    return json_encode($value, ($flags | JSON_PARTIAL_OUTPUT_ON_ERROR) | JSON_THROW_ON_ERROR);
}
