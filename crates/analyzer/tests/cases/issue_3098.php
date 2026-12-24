<?php

declare(strict_types=1);

/**
 * @psalm-assert false $condition
 *
 * @throws RuntimeException
 */
function issue_3098_assert_false(mixed $condition): void
{
    if ($condition !== false) {
        throw new RuntimeException('Expected false.');
    }
}

function issue_3098_property(object $e): void
{
    assert(!isset($e->a));
    // @mago-expect analysis:null-property-access
    assert(!isset($e->a->b));
}

function issue_3098_offset(array $a): void
{
    assert(!isset($a[0]));
    // @mago-expect analysis:null-property-access
    assert(!isset($a[0]->value));
}

/**
 * @throws RuntimeException
 */
function issue_3098_docblock(object $e): void
{
    issue_3098_assert_false(isset($e->a));
    // @mago-expect analysis:null-property-access
    issue_3098_assert_false(isset($e->a->b));
}
