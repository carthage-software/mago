<?php

declare(strict_types=1);

function from_string(): GMP
{
    // @mago-expect analysis:too-many-arguments
    return new GMP('5');
}

function zero(): GMP
{
    return new GMP();
}

function from_init(): GMP
{
    return gmp_init(5);
}
