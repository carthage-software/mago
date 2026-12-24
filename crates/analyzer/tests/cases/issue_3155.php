<?php

declare(strict_types=1);

/**
 * @phpstan-assert !=empty $actual
 *
 * @throws InvalidArgumentException
 */
function issue_3155_assert_not_empty(mixed $actual): void
{
    if (empty($actual)) {
        throw new InvalidArgumentException('empty');
    }
}

/**
 * @phpstan-assert-if-true !=empty $actual
 */
function issue_3155_is_not_empty(mixed $actual): bool
{
    return !empty($actual);
}

/**
 * @param list<string> $list
 *
 * @return non-empty-list<string>
 *
 * @throws InvalidArgumentException
 */
function issue_3155_list(array $list): array
{
    issue_3155_assert_not_empty($list);

    return $list;
}

/**
 * @return non-empty-string
 *
 * @throws InvalidArgumentException
 */
function issue_3155_string(?string $value): string
{
    issue_3155_assert_not_empty($value);

    return $value;
}

/**
 * @param list<string> $list
 *
 * @return list<string>
 */
function issue_3155_conditional(array $list): array
{
    if (issue_3155_is_not_empty($list)) {
        return $list;
    }

    return $list;
}
