<?php

function anonymous_class(): void
{
    $object = new class {};

    // @mago-expect analysis:impossible-type-comparison,impossible-condition
    if (is_iterable($object)) {
        echo 'iterable';
    }
}
