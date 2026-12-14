<?php

declare(strict_types=1);

namespace Issue3120;

function issue_3120(Generator $generator): void
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    if (is_array($generator->generate())) {
        echo 'return';
    }

    // @mago-expect analysis:redundant-condition-given-docblock-type(2)
    if (is_array($generator->data)) {
        echo 'property';
    }
}
