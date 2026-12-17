# 唯一ID生成器

它的应用范围非常广泛，任何涉及唯一标识的业务实体，如用户ID、商品ID、内容ID等都需要唯一 ID生成器的帮助，它是服务于业务的核心基建之一。

## 分布式唯一ID

在复杂的系统中，每个业务实体都需要使用ID做唯一标识，以方便进行数据操作。 

### 全局唯一与UUID

RFC 4122 规范中定义了通用唯一识别码(Universally Unique Identifier, UUID ),它是计算机体系中用于识别信息的一个128位标识符。UUID按照标准方法生成时，在实际应用中具有唯一性，UUID重复的概率可以忽略不计。

UUID的标准格式由32个十六进制数字组成，并通过连字符“-”分隔成“8-4-4-4-12”共 36 个字符的形式。例如，6a0d3e6f-a11c-4b7d-bb35-c4c530a456b0、123e4567-e89b-12d3-a456-426655440000

优点：
+ 这种唯一 ID的生成方式足够简单，利用本地计算即可生成全球唯一ID

缺点：
+ UUID字符串需要占用36字节的存储空间，如果每条数据都携带UUID,那么在海量数据场景下存储空间消耗较大。
+ 此外，UUID是无数据规律的长字符串，如果将其用作数据库主键，则会导致数据在磁盘中的位置频繁变动，严重影响数据库的写操作性能。

### 唯一ID生成器的特点

UUID仅适合数据量不大的场景，比如一个存储集群使用UUID标识每个数据分区。 

真正可用于海量数据场景的唯一 ID生成器，除保证ID不可重复外，还应该具有如下特点：
+ 空间占用小：
    + 作为每条数据都携带的字段，唯一 ID不应该占用过多的存储空间。
+ 高并发与高可用性：
    + 唯一 ID生成器是大部分业务服务的重要依赖方，唯一 ID的生成操作需要做到高并发无压力，维持长期高可用性。
+ 唯一 ID可用作数据库主键：
    + 为了不对数据库的写操作造成负面影响，需要保证唯一 ID对数据库主键友好。

### 单调递增与趋势递增

+ 单调递增：
    + T表示绝对时间点，如果\\(T_{n+1}\gt T_n\\),则一定有\\(F(T_{n+1}) \gt F(T_n)\\)。
    + 如果唯一 ID生成器生成的ID单调递增，则说明下一次获取到的ID 一定大于上一次获取到的ID。
+ 趋势递增：
    + 如果\\(T_{n+1}\gt T_n\\),则大概率有\\(F(T_{n+1}) \gt F(T_n)\\)
    + 虽然在一小段时间内数据有乱序的情况，但是从整体趋势上看，数据是递增的。

受限于全局时钟、延迟等分布式系统问题，单调递增的唯一 ID生成器的设计方案往往会有较大的局限性，与此相比，趋势递增的唯一 ID生成器更受业界欢迎。

## 单调递增的唯一ID

唯一 ID生成器本身也是一个服务，为了生成单调递增的唯一 ID,这个服务需要使用某种存储系统记录可分配的唯一 ID

Redis和其他数据库都可以达到这个目的。

### Redis INCRBY命令

[Redis String数据结构](../redis/数据类型.md#string)

由于Redis具备高性能，且INCRBY命令执行的时间复杂度是O(1),所以基于Redis INCRBY命令实现的唯一 ID生成器性能表现很好，不过还有优化的空间。
唯一 ID生成器服务可以每次从Redis中批量获取ID并存储到本地内存中，当业务服务请求到来时，直接从本地内存返回最小可用的IDO如果本地内存中没有可用的ID,则再次从Redis中批量获取。

不过，Redis主要用作缓存，它并不具有严格的数据持久化能力。如果最新的唯一 ID数据丢失，则很容易生成重复的ID,给业务服务带来难以估计的风险。

如果采用Redis主从架构呢？依然无法彻底解决ID重复的问题，因为Redis主从复制是异步的，即Redis主节点无法确定从节点是否已经复制了某数据。

### 基于数据库的自增主键

生成单调递增的唯一 ID的另一种方式是基于数据库的自增主键。

为了保证高可用性，数据库采用主从架构，同时主从数据复制采用半同步复制或MGR(MySQL组复制)的机制，这样每次将新数据插入数据库主节点时，主节点都会将新数据同步复制到从节点。
如果数据库主节点宕机，那么从节点可以立刻代替主节点对外提供服务，唯一 ID生成器服务不会因为访问从节点而生成重复的ID

### 高可用架构

如果批量生成唯一 ID的生成器服务有多个实例对外提供服务，则无法生成单调递增的唯一 ID。


假设唯一 ID生成器服务初次启动并有两个实例接收业务请求。
1. T1时刻实例A收到请求1,于是从数据库中批量获取10个唯一 ID,即1〜10,将其缓存到本地，然后为请求1返回ID=1。
2. T2时刻实例B收到请求2,也从数据库中批量获取10个唯一 ID,即11〜20,将其缓存到本地，然后为请求2返回ID=11
3. T3时刻实例A收到请求3,于是返回本地可用的ID=2
4. T4时刻实例B收到请求4,于是返回本地可用的ID=12

唯一ID生成器服务依次生成的ID是不满足单调递增的1、11、2、12,而是趋势递增的，所以此服务在任何时刻只能有一个实例对外提供服务。
而服务只有一个实例，则意味着这个服务的可用性较差。
为了提高唯一 ID生成器服务的可用性，可以增加一个备用实例：此实例日常不对外提供服务，仅当工作实例宕机后，它才接替工作实例处理业务请求。

> 无论是否采用批量获取ID的思路，单调递增的唯一 ID生成器都始终无法支持高并发访问，这是单调递增的唯一 ID不被广泛使用的最主要原因。

如果不批量获取ID,则意味着每个业务请求都会写数据库，数据库难以承受高并发写入操作，性能表现不佳，甚至可能会被击垮；而如果批量获取ID,虽然数据库访问量级降低了，但是ID生成器服务只能有一个工作实例，单实例所能承载的并发量级非常有限，服务失去了可扩展性。
相比之下，唯一 ID生成器能被广泛接受的实现方式是生成趋势递增的唯一 ID

## 趋势递增唯一ID：基于时间戳

时间戳是指计算机维护的从1970年1月1日开始到当前时间经过的秒数，并且随着时间的流逝而逐步递增

### 正确使用时间戳

对于基于时间戳的唯一 ID,应该继续考虑高并发与分布式环境下的其他变量。例如：
+ 服务实例：
    + 同一时间业务请求1和业务请求2分别从ID生成器服务实例A和服务实例B获取唯一 ID,为了防止生成重复的ID,在唯一 ID上应该对服务实例的差别有所体现。
+ 请求：
    + 同一时间业务请求1和业务请求2从ID生成器服务实例A获取唯一 ID, 在唯一 ID上应该区分这两个请求

假设我们期望唯一 ID生成器可以正常提供服务50年（已经很久了），总计1,576,800,000s,那么实际上使用31位整数即可表示时间戳。即使采用毫秒精度的时间戳，41位整数也已经足够使用。
所以，我们只记录唯一 ID生成器从上线时间到当前时间的**相对时间戳**即可。

一个整数的大小优先由数字的高位决定。所以，时间戳应该被设置到唯一 ID的高位，这样才能保证随着时间的推移唯一 ID趋势递增。

### 雪花（Snowflake）算法的原理

Snowflake算法的原理是将分布式环境下的各变量按数位组合成64位的long类型数字生成唯一 ID。

这些分段从高位到低位依次如下：
+ 1位：符号位，固定值为0,用于保证生成的long类型ID是正整数。
+ 41位：存储当前时间与指定时间(可以是上线时间)的毫秒差值，从指定时间开始可运行\\(2^{41} \div (1000 \times 60 \times 60 \times 24 \times 365) \approx 69\\)年。
+ 5位：用于区分不同的机房，最多支持\\(2^5 = 32\\)个机房。
+ 5位：用于区分ID生成器服务的不同实例，支持\\(2^5 = 32\\)个实例。
    + 不过，这5位与前5位共享10位存储空间一如果是单机房环境，则无须区分不同的机房，可以用10位来区分ID生成器服务的不同实例，即支持1024个服务实例；
    + 如果最多会建设6个机房，则区分不同的机房只需3位，可以用剩下的7位来区分ID生成器服务的不同实例。
+ 12位：最后12位用于区分单个ID生成器服务实例在**同一毫秒内**生成的唯一 ID, 最多支持\\(2^{12} = 4096\\)个唯一 ID,即单个服务实例1s可支持约410万个唯一 ID生成请求。

### 雪花算法的灵活应用

不是必须使用41位表示毫秒级时间戳、5位表示机房、5位表示服务实例、12位表示同一毫秒内的并发请求，而是应该按照实际的业务情况进行灵活调整。

Snowflake算法要求人工指定系统初始时间、机房ID和服务实例ID。
+ 系统初始时间，可以设置为唯一 ID生成器服务上线的时间；
+ 机房ID,很容易人为指定，如指定北京机房 ID为1,深圳机房ID为2,上海机房ID为3；
+ 服务实例ID,由于唯一 ID生成器服务本身涉及功能迭代、扩容、缩容，服务实例的集合相对动态，所以直接人工指定服务实例ID不太现实，我们需要找到一种自动化的方式，为目前在线的唯一 ID生成器服务的不同实例分配服务实例ID。


### 分配服务实例ID

为了保证生成的ID的唯一性，应该为ID生成器服务的不同实例分配不同的服务实例ID ( worker ID )

可以创建一个自增表，存储ip地址，然后将自增id作为worker id

etcd是一个高可用的键值存储系统，通常用于服务发现、分布式锁、Leader选举、消息订阅和发布等场景中。
etcd提供了 Revision机制：一个etcd集群有一个全局数据版本号Revision,当集群内任何数据发生变更(创建、删除、修改)时，Revision值都会加1。
etcd保证Revision全局单调递增，任何一次数据变更都对应唯一的Revision值。etcd中存储的每个键值数据都会维护两个与Revision相关的版本。
+ create revision:键值数据被首次创建时，记录此时的Revision值。
+ mod_revision：键值数据被修改时，记录此时的Revision值。

使用etcd为服务实例分配worker ID的方案就依赖create revision字段：
每个服务实例都向etcd中写入一个代表自己的键值，然后与其他服务实例比较create_revision的大小。
如果有M个服务实例的create_revision小于此服务实例的create_revision,则说明在此服务实例启动前已经有M个服务实例相继启动过,于是将此服务实例的worker ID设置为M。
服务实例从etcd中获取worker ID的流程如下：
1. 当唯一 ID生成器服务实例启动时，将携带本地IP地址在etcd集群中创建新的键值 “worker_id_(IP)”
2. 此服务实例从etcd中获取所有前缀为“worker_id_”的键值列表。
3. 对所获取到的键值列表按照create_revision从小到大的顺序排列。
4. 将此服务实例的键值在排序后的键值列表中的下标位置作为其worker ID

### 时钟回拨问题与解决方案

当唯一 ID生成器服务的某个实例收到请求时，首先计算出此时的毫秒时间戳millis,然后与上一次请求的毫秒时间戳svr.millisPassed进行比较，如果 millis小于svr.millisPasseds,则说明发生了时钟回拨。当发生时钟回拨时，可以采取如下措施防止生成重复的ID
+ 如果回拨的时间较短（如10ms）,则阻塞请求一段时间后再重新执行。
+ 如果回拨的时间较长，则阻塞请求不可取，此时服务实例可以直接拒绝请求。

另外，还有一种建议的做法是对唯一 ID生成器服务的全部实例直接关闭NTP时钟同步功能，防止发生时钟回拨。
关闭NTP时钟同步功能，虽然可能会导致一些服务实例发生大幅度的时钟漂移，但是我们可以选择从服务集群中摘除这些服务实例。

### 最终架构

基于Snowflake算法的唯一 ID生成器服务的最终架构如下所述：
+ 每个机房都单独编号。
+ 在每个机房内都部署一个worker ID分配器，可以基于数据库或etcd等。
+ 在每个机房内都部署若干唯一 ID生成器服务实例，这些服务实例每次启动时都从本机房的worker ID分配器中获取worker ID
+ 每个服务实例都在本地维护当前毫秒时间戳和毫秒内并发数，并与机房编号、worker ID 一起作为输入参数,执行Snowflake算法生成唯一 ID。

## 趋势递增的唯一ID：基于数据库的自增主键

基于数据库的自增主键也可以生成趋势递增的唯一 ID,且由于唯一 ID不与时间戳关联，所以不会受到时钟回拨问题的影响

### 分库分表架构

分库分表架构将自增主键的自增步长与分表个数强行绑定，所以系统整体的可扩展性较差，无法对数据库进行任何扩容操作。也就是说，这个方案只适合不需要扩容的场景

```mermaid
flowchart TD
    %% 顶部节点与备注
    Note["自增步长=5"]
    A[业务服务]
    
    %% 使用不可见连线将备注固定在上方
    Note ~~~ A

    %% 中间数据库节点 (使用圆柱体形状)
    DB1[(数据库<br>子表1)]
    DB2[(数据库<br>子表2)]
    DB3[(数据库<br>子表3)]
    DB4[(数据库<br>子表4)]
    DB5[(数据库<br>子表5)]

    %% 底部信息节点
    B1["初始值为1<br>1,6,11,16,21,<br>......<br>每次主键+5"]
    B2["初始值为2<br>2,7,12,17,22,<br>......<br>每次主键+5"]
    B3["初始值为3<br>3,8,13,18,23,<br>......<br>每次主键+5"]
    B4["初始值为4<br>4,9,14,19,24,<br>......<br>每次主键+5"]
    B5["初始值为5<br>5,10,15,20,25,<br>......<br>每次主键+5"]

    %% 连线：业务服务到数据库 (带箭头)
    A --> DB1
    A --> DB2
    A --> DB3
    A --> DB4
    A --> DB5

    %% 连线：数据库到底部信息 (无箭头直线)
    DB1 --- B1
    DB2 --- B2
    DB3 --- B3
    DB4 --- B4
    DB5 --- B5

    %% 样式定义
    %% 底部框虚线样式
    classDef dashedBox stroke-dasharray: 5 5, fill:transparent, stroke:#333, stroke-width:1px;
    class B1,B2,B3,B4,B5 dashedBox;
    
    %% 备注文字无边框样式
    classDef plainNote fill:none, stroke:none, font-weight:bold;
    class Note plainNote;
```

### 批量缓存架构

既然生成的唯一 ID是趋势递增的，那么唯一 ID生成器服务可以有任意多个服务实例。

如图所示，每个服务实例都从数据库中批量获取ID并缓存到本地；同时，为了保证数据库主从切换不会生成重复的ID,数据库主从节点采用半同步复制或MGR方式同步最新数据。
```mermaid
flowchart TD
    %% 顶层业务服务节点
    A[业务服务]

    %% 中间实例节点（使用HTML嵌套边框来模拟原图样式）
    I1["<div style='padding: 10px; min-width: 120px;'><b>实例1</b><br><br><div style='border: 1px solid #333; padding: 5px; border-radius: 4px;'>可用ID: [1, 10]</div></div>"]
    I2["<div style='padding: 10px; min-width: 120px;'><b>实例2</b><br><br><div style='border: 1px solid #333; padding: 5px; border-radius: 4px;'>可用ID: [11, 20]</div></div>"]
    I3["<div style='padding: 10px; min-width: 120px;'><b>实例3</b><br><br><div style='border: 1px solid #333; padding: 5px; border-radius: 4px;'>......</div></div>"]

    %% 底层数据库节点（圆柱体形状）
    DB_Master[(数据库<br>主节点)]
    DB_Slave[(数据库<br>从节点)]

    %% 连线关系
    A --> I1
    A --> I2
    A --> I3

    I1 --> DB_Master
    %% 中间的线带上“批量获取ID”标签
    I2 -->|批量获取ID| DB_Master
    I3 --> DB_Master

    %% 主从复制虚线
    DB_Master -.->|半同步复制<br>或 MGR| DB_Slave

    %% 样式调整，让节点背景干净一些
    classDef default fill:#fff,stroke:#333,stroke-width:1px,color:#333;
```

## 美团点评开源方案：Leaf

Leaf是美团点评公司基础研发平台推出的一个唯一 ID生成器服务，其具备高可靠性、低延迟、全局唯一等特点

Leaf根据不同业务的需求分别实现了 Leaf-segment和Leaf-snowflake两种方案，前者基于数据库的自增主键，后者基于Snowflake算法。

### Leaf-segment方案

与前述的批量缓存架构方案类似，只不过它没有依赖数据库的自增主键，而是在数据库中为每个业务场景都记录目前可用的唯一 ID号段。

| 字段名 | 类型 | 含义 |
| --- | --- | --- |
| `biz_tag` | `varchar(128)` | 主键，用于区分不同的业务方 |
| `max_id` | `bigint(20)` | 此 biz_tag 业务目前被分配的最大唯一 ID |
| `step` | `int(11)` | 下一次生成多少个唯一 ID |
| `desc` | `varchar(256)` | 用于描述业务信息，非核心数据 |
| `update_time` | `timestamp` | 记录每次生成唯一 ID 的时间戳 |

当某业务请求携带biz_tag访问Leaf服务时，数据库会通过执行如下语句生成唯一 ID：
```SQL
BEGIN
UPDATE table SET max_id=max_id+step WHERE biz_tag=xxx
SELECT tag, max_id, step FROM table WHERE biz_tag=xxx
COMMIT
```

```mermaid
%%{init: {'flowchart': {'htmlLabels': true, 'curve': 'linear'}}}%%
flowchart TD
    %% 顶部业务服务节点
    S1[业务服务]
    S2[业务服务]

    %% 左侧标签集合（梯形框）
    Tags[/"pay_ordertag<br>waimai_ordertag<br>banma_ordertag<br>test_tag"/]

    %% 中间三个 Leaf 节点
    L1[Leaf<br><small>test_tag:<br>1~1000</small>]
    L2[Leaf<br><small>test_tag:<br>1001~2000</small>]
    L3[Leaf<br><small>test_tag:<br>2001~3000</small>]

    %% 数据库主节点
    DB[(数据库<br>Master)]

    %% 底部数据表（单行HTML、显式内联样式、&nbsp;占位防止缺列）
    Table["<table style='border-collapse:collapse;min-width:620px;text-align:center;font-size:13px;'><tr><th style='border:1px solid #333;padding:6px 14px;min-width:130px;'>biz_tag</th><th style='border:1px solid #333;padding:6px 14px;min-width:80px;'>max_id</th><th style='border:1px solid #333;padding:6px 14px;min-width:80px;'>step</th><th style='border:1px solid #333;padding:6px 14px;min-width:100px;'>desc</th><th style='border:1px solid #333;padding:6px 14px;min-width:120px;'>update_time</th></tr><tr><td style='border:1px solid #333;padding:6px 14px;'>pay_ordertag</td><td style='border:1px solid #333;padding:6px 14px;'>3000</td><td style='border:1px solid #333;padding:6px 14px;'>1000</td><td style='border:1px solid #333;padding:6px 14px;'>&nbsp;</td><td style='border:1px solid #333;padding:6px 14px;'>&nbsp;</td></tr><tr><td style='border:1px solid #333;padding:6px 14px;'>waimai_ordertag</td><td style='border:1px solid #333;padding:6px 14px;'>10000</td><td style='border:1px solid #333;padding:6px 14px;'>2000</td><td style='border:1px solid #333;padding:6px 14px;'>&nbsp;</td><td style='border:1px solid #333;padding:6px 14px;'>&nbsp;</td></tr><tr><td style='border:1px solid #333;padding:6px 14px;'>banma_ordertag</td><td style='border:1px solid #333;padding:6px 14px;'>20000</td><td style='border:1px solid #333;padding:6px 14px;'>20000</td><td style='border:1px solid #333;padding:6px 14px;'>&nbsp;</td><td style='border:1px solid #333;padding:6px 14px;'>&nbsp;</td></tr><tr><td style='border:1px solid #333;padding:6px 14px;'>test_tag</td><td style='border:1px solid #333;padding:6px 14px;'>3000</td><td style='border:1px solid #333;padding:6px 14px;'>1000</td><td style='border:1px solid #333;padding:6px 14px;'>&nbsp;</td><td style='border:1px solid #333;padding:6px 14px;'>&nbsp;</td></tr></table>"]

    %% 左侧标签指向第一个 Leaf
    Tags --- L1

    %% 两个业务服务交叉连接到三个 Leaf
    S1 -->|"get ${biz_tag}"| L1
    S1 --> L2
    S1 --> L3

    S2 --> L1
    S2 --> L2
    S2 --> L3

    %% Leaf 汇聚到数据库 Master
    L1 --> DB
    L2 -->|"更新号段"| DB
    L3 --> DB

    %% 数据库指向底部表结构
    DB --- Table

    %% 样式：隐藏表格外层节点边框
    classDef noBorder fill:none,stroke:none;
    class Table noBorder;

    classDef default fill:#fff,stroke:#333,stroke-width:1px,color:#333;
```

当某业务请求发现唯一 ID号段用完时，再从数据库中批量获取新的唯一 ID号段。如果此时数据库发生网络抖动或慢查询，则会导致访问数据库的业务请求被阻塞，整个服务的响应变慢

Leaf-segment方案针对这个问题做了优化：当使用可用的唯一 ID号段到达某个检查点时，Leaf服务实例就异步地从数据库中获取下一个可用的唯一 ID号段，而不需要等到唯一 ID号段用完才访问数据库，这样可以防止唯一 ID号段用完时阻塞业务请求。

具体来说，Leaf服务实例内部有两个唯一 ID号段缓存区，其中第一个缓存区用于对外提供服务，业务请求从这里获取唯一 ID；
第二个缓存区用于提前向数据库加载下一个可用的唯一 id号段。
当第一个缓存区已经下发10%可用的唯一 ID时，Leaf服务实例将启动一个线程异步访问数据库，并将获取到的下一个可用的唯一 ID号段保存到第二个缓存区。
这样一来，当某业务请求发现第一个缓存区中已无可用的唯一 ID时，Leaf服务实例就直接切换到第二个缓存区继续下发可用的唯一 ID,如此循环往复，业务请求不会被阻塞在访问数据库的过程中。

### Leaf-snowflake方案

使用Leaf-segment方案可以生成趋势递增的唯一 ID,但是ID值会反映实际的数据量，并不适用于订单ID生成的场景。

> 如果将此方案应用在订单ID生成的场景中，则很容易被竞品公司计算出订单的总量，这等于把业务的数据表现直接实时暴露给其他公司。

这个方案和前述的基于时间戳的方案类似。

Leaf-snowflake方案在唯一 ID的设计上完全沿用Snowflake算法，即使用“1+41+10+12”的方式组装ID；
至于worker ID的分配问题，Leaf-snowflake方案借助了 ZooKeeper持久顺序节点的特性，每个Leaf服务实例都会在ZooKeeper的leaf forever节点下注册一个持久顺序节点，将对应的顺序数字作为worker ID

Leaf-snowflake方案分配worker ID的流程如下：
1. Leaf服务实例启动时，连接ZooKeeper
2. 服务实例查询leaf_forever节点是否存在。如果不存在，则跳至第4步，否则继续。
3. 服务实例读取leaf_forever节点下的子节点列表，然后根据自身的IP地址和端口号遍历子节点列表，查询自己是否注册过子节点。
4. 如果未找到子节点，则实例在leaf_forever节点下创建子节点，将所得到的节点后缀序号作为worker ID
5. 如果找到子节点，则将此子节点的后缀序号取出作为worker ID。
6. 获取到worker ID后，Leaf服务实例就启动成功了；否则，启动失败。

Leaf服务实例在获取到worker ID后会将其保存到本地文件中，这样可以做到对ZooKeeper的弱依赖。将来，如果ZooKeeper出现故障，而此时Leaf服务实例恰好重启，那么就可以从本地文件中得到worker ID,避免了无法正常启动的问题。

每个Leaf服务实例都会每隔3s将自身的系统时间上报到其在leaf_forever节点下注册的子节点，并且还会在另一个ZooKeeper节点leaf^temporary下创建一个临时节点，leaf temporary下的临时节点列表代表了此时正在运行的Leaf服务实例集合。

Leaf服务实际上与两个ZooKeeper父节点交互：leaf_forever节点与leaf_temporary节点

Leaf_snowflake方案使用这两个节点来解决时钟回拨问题，具体的工作流程如下。
1. 如果Leaf服务实例在leaf_forever节点下未注册持久顺序节点，那么在注册节点时将顺便写入自身的系统时间。
2. 如果Leaf服务实例已在leaf_forever节点下注册持久顺序节点，则对比持久顺序节点记录的时间与自身的系统时间。如果自身的系统时间更小，则认为发生了时钟回拨，服务实例启动失败。
3. 否则，获取leaf_temporary节点下的所有临时节点信息，然后向这些临时节点代表的Leaf服务实例发送RPC请求查询它们的系统时间，并计算出平均时间，用于表示Leaf服务集群的系统时间。
4. 如果平均时间与Leaf服务实例自身的系统时间的差值小于某个阈值，则认为本服务实例的系统时间是准确的，服务实例可以正常启动。
5. 否则，说明本服务实例的系统时间相较于Leaf集群中的其他服务实例发生了大幅度的时钟漂移，服务实例启动失败。
6. 启动成功的Leaf服务实例每隔3s将自身的系统时间上报到在leaf_forever节点下注册的持久顺序节点。

Leaf-snowflake方案通过检查服务实例上报的自身系统时间和其他Leaf服务实例的平均时间来解决时钟回拨问题，按照美团点评公司技术博客中的说法，这个策略有效地避免了时钟回拨对业务造成的影响。另外，此方案也建议关闭NTP时钟同步功能。

## 小结

分布式唯一 ID应该具备占用空间小、可用作数据库主键的能力，所以一般用递增的long类型整数来表示。

递增可以分为单调递增和趋势递增。
由于单调递增的唯一 ID生成器服务无法兼顾高可用性和高性能，所以应用相对具有局限性。
