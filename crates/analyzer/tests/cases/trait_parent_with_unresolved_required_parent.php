<?php

declare(strict_types=1);

/** @require-extends NonExistentRequiredParent */
trait RequiresMissingParent
{
    public function run(): void
    {
        parent::run();
    }
}
