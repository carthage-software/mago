<?php

declare(strict_types=1);

class NestedTemplateMarker
{
    public function mark(): void {}
}

/**
 * @template TF of NestedTemplateMarker
 * @param TF $x
 */
function nested_template_outer(object $x): void
{
    final class NestedTemplateClass
    {
        public function n(object $v): void
        {
            echo $v::class;
        }
    }

    (new NestedTemplateClass())->n($x);

    $anonymous = new class {
        /** @param TF $v */
        public function n(object $v): void
        {
            $v->mark();
        }
    };

    $anonymous->n($x);
}

/**
 * @template TF of NestedTemplateMarker
 * @param TF $x
 */
function nested_template_hidden(object $x): void
{
    final class NestedTemplateHidden
    {
        // @mago-expect analysis:non-existent-class-like
        /** @param TF $v */
        public function n(mixed $v): void
        {
            echo 1;
        }
    }

    echo $x::class;
}
