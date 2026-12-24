<?php

declare(strict_types=1);

/**
 * @method MethodTagForeignKey onDelete(string $action)
 */
class MethodTagForeignKey
{
    /** @param 'cascade'|'restrict' $action */
    public function onDelete(string $action): MethodTagForeignKey
    {
        echo $action;

        return $this;
    }
}

function method_tag_calls(): void
{
    (new MethodTagForeignKey())->onDelete('cascade');

    // @mago-expect analysis:invalid-argument
    (new MethodTagForeignKey())->onDelete('cascad');
}
