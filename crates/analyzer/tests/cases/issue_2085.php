<?php

declare(strict_types=1);

/** @param 1|2 $a */
function foo(int $a): void
{
    /** @mago-expect analysis:redundant-condition-given-docblock-type */
    /** @mago-expect analysis:docblock-type-contradiction */
    if ($a < 0) {
        echo '<0';
    }
}
