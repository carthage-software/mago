<?php

declare(strict_types=1);

trait TraitSelfPropertyLinked
{
    public ?self $next = null;
}

class TraitSelfPropertyNode
{
    use TraitSelfPropertyLinked;
}

class TraitSelfPropertyChild extends TraitSelfPropertyNode
{
    public function next(): ?TraitSelfPropertyChild
    {
        // @mago-expect analysis:less-specific-return-statement
        return $this->next;
    }

    public function nextNode(): ?TraitSelfPropertyNode
    {
        return $this->next;
    }
}

trait TraitSelfPropertyInstance
{
    public static ?self $instance = null;
}

class TraitSelfPropertyStaticNode
{
    use TraitSelfPropertyInstance;
}

class TraitSelfPropertyStaticChild extends TraitSelfPropertyStaticNode
{
    public static function instance(): ?TraitSelfPropertyStaticChild
    {
        // @mago-expect analysis:less-specific-return-statement
        return self::$instance;
    }

    public static function instanceNode(): ?TraitSelfPropertyStaticNode
    {
        return self::$instance;
    }
}
