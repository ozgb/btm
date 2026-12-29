//! The open list: a binary heap of the nodes by `f`. The gate compares the nodes, the items and the free list byte for byte, so
//! each operation is as `specs/pathfinding.md` ("The open list") has it.
use crate::region::{g_blockBase, Item, Point, Region};
use btm_abi::{record, BlockRef, Field, Pod, Record};

record! {
    pub struct Node: 20 {
        /// The node's place in the items, or while it is free the next free node.
        index: i32 = 0,
        data: NodeData = 4,
        g: i32 = 8,
        f: i32 = 12,
        penalty: i16 = 16,
        steps: i16 = 18,
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct NodeData {
    pub cell: Point,
    /// The cost so far.
    pub g: i32,
    /// The cost so far and the estimate of the rest.
    pub f: i32,
    pub penalty: i16,
    /// The length of the straight run that reached the node.
    pub steps: i16,
}

// SAFETY: integers with no padding between them.
unsafe impl Pod for NodeData {}

const NO_NODE: i32 = -1;

impl Region {
    #[inline]
    pub fn node(self, number: u32) -> Node {
        // SAFETY: the pool follows the settings, and the callers have numbers of its nodes.
        unsafe { Node::at(self.addr() + Region::SIZE + Node::SIZE * number) }
    }

    #[inline]
    pub fn number(self, node: Node) -> u32 {
        (node.addr() - self.addr() - Region::SIZE) / Node::SIZE
    }

    #[inline]
    fn item(self, place: i32) -> Field<BlockRef<Node>> {
        self.part::<Item>(self.items_at(), place as u32).node()
    }

    #[inline]
    fn node_at(self, place: i32) -> Node {
        // SAFETY: the items of the open list refer to nodes of the pool.
        let node = unsafe { Node::at(g_blockBase.get().wrapping_add(self.item(place).get().offset())) };
        // Rounded down to a node: once the pool was full (Q6), `place` can be -1, whose word is the pool's and no reference.
        self.node(self.number(node))
    }

    #[inline]
    fn place(self, node: Node, place: i32) {
        self.item(place).set(BlockRef::to(node, g_blockBase.get()));
        node.index().set(place);
    }

    /// The length of the open list, less the node taken from it that is still in place.
    pub fn open_count(self) -> i32 {
        self.count().get() - self.top_popped().get()
    }

    /// Empties the open list for a new search.
    pub fn clear_open_list(self) {
        self.count().set(0);
        self.used().set(0);
        self.top_popped().set(0);
        self.free_head().set(NO_NODE);
    }

    fn sift_up(self, mut place: i32) {
        if place == 0 {
            return;
        }
        let node = self.node_at(place);
        let f = node.f().get();
        while place > 0 {
            let parent_place = (place - 1) / 2;
            let parent = self.node_at(parent_place);
            if f >= parent.f().get() {
                break;
            }
            self.place(parent, place);
            place = parent_place;
        }
        self.place(node, place);
    }

    fn sift_down(self, mut place: i32) {
        let node = self.node_at(place);
        let f = node.f().get();
        let count = self.count().get();
        loop {
            let (left, right) = (2 * place + 1, 2 * place + 2);
            let child_place = if right < count && self.node_at(right).f().get() < self.node_at(left).f().get() {
                right
            } else if left < count {
                left
            } else {
                break;
            };
            let child = self.node_at(child_place);
            if child.f().get() >= f {
                break;
            }
            self.place(child, place);
            place = child_place;
        }
        self.place(node, place);
    }

    fn remove(self, node: Node) {
        let place = node.index().get();
        node.index().set(self.free_head().get());
        self.free_head().set(self.number(node) as i32);
        let count = self.count().get() - 1;
        self.count().set(count);
        if place < count {
            self.place(self.node_at(count), place);
            self.sift_down(place);
        }
    }

    /// Adds a node, or returns `None` when the pool is full.
    pub fn push(self, data: NodeData) -> Option<Node> {
        if self.top_popped().get() != 0 {
            let node = self.node_at(0);
            node.data().set(data);
            self.sift_down(0);
            self.top_popped().set(0);
            return Some(node);
        }
        let count = self.count().get();
        if count == self.capacity().get() && count == self.grow() {
            return None;
        }
        let node = match self.free_head().get() {
            NO_NODE => {
                let used = self.used().get();
                self.used().set(used + 1);
                self.node(used as u32)
            }
            free => {
                let node = self.node(free as u32);
                self.free_head().set(node.index().get());
                node
            }
        };
        node.data().set(data);
        self.place(node, count);
        self.count().set(count + 1);
        self.sift_up(count);
        Some(node)
    }

    /// Raises the capacity, up to the pool's size, and returns it.
    fn grow(self) -> i32 {
        let capacity = self.capacity().get();
        let capacity = capacity.wrapping_add(capacity / 2).wrapping_add(16).min(self.node_limit().get());
        self.capacity().set(capacity);
        if self.pool().get().is_null() {
            self.pool().set(self.reference(self.pool_at().get()));
            self.items().set(self.reference(self.items_at().get()));
        }
        capacity
    }

    /// Restores the order after the `f` of `node` fell.
    pub fn lower(self, node: Node) {
        if self.top_popped().get() == 0 {
            self.sift_up(node.index().get());
            return;
        }
        let taken = self.node_at(0);
        self.sift_up(node.index().get());
        if taken.index().get() != 0 {
            self.top_popped().set(0);
            self.remove(taken);
        }
    }

    /// Takes the best node. It stays in place until the next `push` or `take`.
    pub fn take(self) -> Node {
        if self.top_popped().get() != 0 {
            self.top_popped().set(0);
            self.remove(self.node_at(0));
        }
        self.top_popped().set(1);
        self.node_at(0)
    }
}
