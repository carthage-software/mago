<?php

declare(strict_types=1);

/**
 * @param int<0, 10> $v
 */
function unary_operators_keep_docblock_origin($v): void
{
    // @mago-expect analysis:docblock-type-contradiction
    if (is_string(~$v)) {
        echo 'a';
    }

    // @mago-expect analysis:docblock-type-contradiction
    if (is_string(-$v)) {
        echo 'b';
    }

    // @mago-expect analysis:docblock-type-contradiction(2)
    if (is_string(++$v)) {
        echo 'c';
    }

    // @mago-expect analysis:docblock-type-contradiction(2)
    if (is_string(--$v)) {
        echo 'd';
    }

    $v++;
    // @mago-expect analysis:docblock-type-contradiction(2)
    if (is_string($v)) {
        echo 'e';
    }
}
