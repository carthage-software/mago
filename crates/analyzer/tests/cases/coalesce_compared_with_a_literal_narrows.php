<?php

declare(strict_types=1);

function coalesce_compared_with_a_literal_name(?string $name): string
{
    return ($name ?? '') !== '' ? $name : 'anonymous';
}

/**
 * @param non-empty-string $value
 */
function coalesce_compared_with_a_literal_takes_non_empty(string $value): void
{
    echo $value;
}

function coalesce_compared_with_a_literal_not_default(?string $value): void
{
    if (($value ?? '') !== '') {
        coalesce_compared_with_a_literal_takes_non_empty($value);
    }
}

function coalesce_compared_with_a_literal_is_default(?int $value): int
{
    if (($value ?? -1) === -1) {
        return 0;
    }

    return $value;
}

/**
 * @param array{key?: string} $values
 */
function coalesce_compared_with_a_literal_offset(array $values): string
{
    return ($values['key'] ?? 0) !== 0 ? $values['key'] : '';
}

function coalesce_compared_with_a_literal_on_the_left(?string $name): string
{
    return 'admin' === ($name ?? 'guest') ? $name : 'other';
}

/**
 * @throws InvalidArgumentException
 */
function coalesce_compared_with_a_literal_keeps_a_mixed_base(mixed $data): void
{
    if (($data['key'] ?? '') === '') {
        if (!is_array($data)) {
            throw new InvalidArgumentException('Not an array.');
        }
    }
}
