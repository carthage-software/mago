<?php

declare(strict_types=1);

/**
 * @template ExpectedType
 *
 * @param ExpectedType $expected
 *
 * @phpstan-assert =ExpectedType $actual
 */
function issue_3119_assert_same(mixed $expected, mixed $actual): void
{
    assert($expected === $actual);
}

/** @phpstan-assert array<string, string> $value */
function issue_3119_assert_links(mixed $value): void
{
    assert(is_array($value));
}

/** @param array<string, mixed> $row */
function issue_3119(array $row): mixed
{
    // @mago-expect analysis:possibly-undefined-string-array-index
    issue_3119_assert_links($row['_links']);

    issue_3119_assert_same(
        [
            // @mago-expect analysis:possibly-undefined-string-array-index
            'created_at' => $row['created_at'],
            '_links' => ['bill' => '/bills/1'],
        ],
        $row,
    );

    return $row['created_at'];
}
