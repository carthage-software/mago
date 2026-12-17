<?php

declare(strict_types=1);

final class CatchReassignInner
{
    public function value(): string
    {
        return '';
    }
}

final class CatchReassignOuter
{
    public null|CatchReassignInner $inner = null;
}

/**
 * @throws RuntimeException
 */
function catch_reassign_may_throw(): void
{
    if (rand(0, 1) === 1) {
        throw new RuntimeException();
    }
}

function catch_reassign(CatchReassignOuter $outer): string
{
    if ($outer->inner === null) {
        return '';
    }

    try {
        catch_reassign_may_throw();
    } catch (RuntimeException) {
        $outer = new CatchReassignOuter();
    }

    // @mago-expect analysis:possible-method-access-on-null
    return $outer->inner->value();
}

function catch_keeps_property(CatchReassignOuter $outer): string
{
    if ($outer->inner === null) {
        return '';
    }

    try {
        catch_reassign_may_throw();
    } catch (RuntimeException) {
        echo 'failed';
    }

    return $outer->inner->value();
}
