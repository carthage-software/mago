<?php

declare(strict_types=1);

final class FinallyLeavesFailure extends Exception {}

final class FinallyLeavesOther extends Exception {}

/**
 * @throws FinallyLeavesOther
 */
function finally_that_always_throws_replaces_the_exception(): void
{
    try {
        throw new FinallyLeavesFailure();
    } finally {
        throw new FinallyLeavesOther();
    }
}

function finally_that_always_returns_discards_the_exception(): int
{
    try {
        throw new FinallyLeavesFailure();
    } finally {
        return 1;
    }
}

function finally_that_throws_is_reported(): void
{
    try {
        echo 1;
    } finally {
        // @mago-expect analysis:unhandled-thrown-type
        throw new FinallyLeavesFailure();
    }
}
