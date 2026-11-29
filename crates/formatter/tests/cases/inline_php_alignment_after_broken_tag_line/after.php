<div>
                            <span class="exc-item-class" title="<?= $this->escape($e['class']); ?>"><?php if (
                                '' !== $namespace
                            ) { ?><span class="exc-item-namespace"><?= $this->escape(
                                $namespace,
                            ); ?></span><?php } ?><span class="exc-item-name"><?= $this->escape(
                                $shortClass,
                            ); ?></span></span>
            <div class="trace-line <?= $isHidden ? 'trace-from-vendor' : ''; ?> <?= $trace['file']
                ? 'sf-toggle ' . ($displayCodeSnippet ? 'sf-toggle-on' : 'sf-toggle-off')
                : ''; ?>"<?php if (
                $trace['file']
            ) { ?> data-toggle-selector="#trace-html-<?= $index; ?>-<?= $i; ?>" data-toggle-initial="<?= $displayCodeSnippet
                    ? 'display'
                    : ''; ?>"<?php } ?>>
</div>
