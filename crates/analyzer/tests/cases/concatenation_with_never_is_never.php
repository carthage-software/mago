<?php

declare(strict_types=1);

function concatenation_with_never_takes_int(int $_value): void
{
}

/**
 * @param never $never
 */
function concatenation_with_never($never): void
{
    // @mago-expect analysis:no-value
    concatenation_with_never_takes_int($never . 'x');
    // @mago-expect analysis:no-value
    concatenation_with_never_takes_int('x' . $never . 'y');
}
