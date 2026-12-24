<?php

/** @throws Exception */
function may_throw(): void
{
    if (rand(0, 1)) {
        throw new Exception('boom');
    }
}

final class Holder
{
    public function __construct(
        public readonly string $v,
    ) {}
}

function read_property_in_catch(Holder $o): void
{
    try {
        may_throw();
        if ($o->v !== 'a') {
            return;
        }

        echo 'narrowed';
    } catch (Exception $e) {
        $t = $o->v;
        if ($t === 'a') {
            echo 'is a';
        }

        echo strlen($t);
    }
}
