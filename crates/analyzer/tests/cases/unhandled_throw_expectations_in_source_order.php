<?php

declare(strict_types=1);

final class BoomG extends RuntimeException
{
}

final class BoomH extends RuntimeException
{
}

/** @throws BoomG */
function throws_g(): void
{
    throw new BoomG();
}

/** @throws BoomH */
function throws_h(): void
{
    throw new BoomH();
}

function first_expectation_takes_the_first_throw(Throwable $throwable): void
{
    // @mago-expect analysis:unhandled-thrown-type
    throws_h();

    // @mago-expect analysis:unhandled-thrown-type
    throws_g();

    // @mago-expect analysis:unhandled-thrown-type
    throw $throwable;
}
